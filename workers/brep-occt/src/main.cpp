#include <algorithm>
#include <array>
#include <cmath>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <iomanip>
#include <iostream>
#include <limits>
#include <map>
#include <sstream>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepGProp.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRepOffsetAPI_ThruSections.hxx>
#include <BRepTools.hxx>
#include <BRep_Tool.hxx>
#include <BRepBndLib.hxx>
#include <Bnd_Box.hxx>
#include <GProp_GProps.hxx>
#include <GeomAPI_PointsToBSpline.hxx>
#include <GeomAbs_Shape.hxx>
#include <Geom_BSplineCurve.hxx>
#include <Poly_Array1OfTriangle.hxx>
#include <Poly_PolygonOnTriangulation.hxx>
#include <Poly_Triangulation.hxx>
#include <STEPControl_StepModelType.hxx>
#include <STEPControl_Writer.hxx>
#include <ShapeFix_Shape.hxx>
#include <Standard_Version.hxx>
#include <TColgp_Array1OfPnt.hxx>
#include <TColStd_Array1OfInteger.hxx>
#include <TopAbs_Orientation.hxx>
#include <TopExp.hxx>
#include <TopExp_Explorer.hxx>
#include <TopLoc_Location.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <TopoDS_Shape.hxx>
#include <TopoDS_Wire.hxx>
#include <gp_Pnt.hxx>

namespace {

constexpr double kPi = 3.14159265358979323846;

struct WingSpec {
    std::string name = "Aero-200 Trainer";
    double span_m = 2.0;
    double root_chord_m = 0.28;
    double tip_chord_m = 0.18;
    double sweep_m = 0.06;
    double dihedral_deg = 3.0;
    double twist_deg = -2.0;
    double thickness_ratio = 0.12;
    double linear_deflection_m = 0.002;
    double angular_deflection_rad = 0.35;
};

std::string read_file_text(const std::string& path) {
    std::ifstream ifs(path, std::ios::binary);
    if (!ifs) {
        throw std::runtime_error("Cannot open input file: " + path);
    }
    std::ostringstream oss;
    oss << ifs.rdbuf();
    return oss.str();
}

bool extract_json_number(const std::string& json, const std::string& key, double& out) {
    const std::string token = "\"" + key + "\"";
    auto pos = json.find(token);
    if (pos == std::string::npos) return false;
    pos = json.find(':', pos + token.size());
    if (pos == std::string::npos) return false;
    ++pos;
    while (pos < json.size() && (json[pos] == ' ' || json[pos] == '\t' || json[pos] == '\r' || json[pos] == '\n')) {
        ++pos;
    }
    char* end_ptr = nullptr;
    const double val = std::strtod(json.c_str() + pos, &end_ptr);
    if (end_ptr == json.c_str() + pos || !std::isfinite(val)) {
        throw std::runtime_error("Invalid non-finite number for key: " + key);
    }
    out = val;
    return true;
}

bool extract_json_string(const std::string& json, const std::string& key, std::string& out) {
    const std::string token = "\"" + key + "\"";
    auto pos = json.find(token);
    if (pos == std::string::npos) return false;
    pos = json.find(':', pos + token.size());
    if (pos == std::string::npos) return false;
    pos = json.find('"', pos + 1);
    if (pos == std::string::npos) return false;
    const auto end = json.find('"', pos + 1);
    if (end == std::string::npos) return false;
    out = json.substr(pos + 1, end - pos - 1);
    return true;
}

WingSpec parse_spec(const std::string& json) {
    WingSpec s;
    extract_json_string(json, "name", s.name);
    extract_json_number(json, "span_m", s.span_m);
    extract_json_number(json, "root_chord_m", s.root_chord_m);
    extract_json_number(json, "tip_chord_m", s.tip_chord_m);
    extract_json_number(json, "sweep_m", s.sweep_m);
    extract_json_number(json, "dihedral_deg", s.dihedral_deg);
    extract_json_number(json, "twist_deg", s.twist_deg);
    extract_json_number(json, "thickness_ratio", s.thickness_ratio);
    extract_json_number(json, "linear_deflection_m", s.linear_deflection_m);
    extract_json_number(json, "angular_deflection_rad", s.angular_deflection_rad);

    if (s.span_m <= 0.0 || s.root_chord_m <= 0.0 || s.tip_chord_m <= 0.0 ||
        s.thickness_ratio <= 0.0 || s.thickness_ratio >= 0.45 ||
        s.linear_deflection_m <= 0.0 || s.angular_deflection_rad <= 0.0) {
        throw std::runtime_error("SINGULARITY_REJECTED: invalid wing parameters");
    }
    return s;
}

// Symmetric 4-digit NACA closed trailing-edge half-thickness formula.
double naca_sym_half_thickness(double xc, double t) {
    const double x = std::clamp(xc, 0.0, 1.0);
    return 5.0 * t * (0.2969 * std::sqrt(x) - 0.1260 * x - 0.3516 * x * x +
                      0.2843 * x * x * x - 0.1036 * x * x * x * x);
}

// Build a smooth closed BSpline airfoil station wire in (X=chord aft, Y=span right, Z=up).
TopoDS_Wire make_airfoil_wire(
    double y_pos,
    double chord,
    double x_le_offset,
    double z_offset,
    double twist_deg,
    double thickness_ratio,
    int half_pts = 28)
{
    const double theta = twist_deg * (kPi / 180.0);
    const double ct = std::cos(theta);
    const double st = std::sin(theta);
    const double pivot_x = 0.25 * chord;

    std::vector<gp_Pnt> pts;
    pts.reserve(2 * half_pts + 1);

    auto transform_pt = [&](double xc, double zc) -> gp_Pnt {
        const double lx = xc * chord - pivot_x;
        const double lz = zc * chord;
        // Positive nose-up twist (+alpha): LE moves +Z, TE moves -Z.
        const double rx = lx * ct + lz * st;
        const double rz = -lx * st + lz * ct;
        return gp_Pnt(x_le_offset + pivot_x + rx, y_pos, z_offset + rz);
    };

    // Upper surface from TE (xc=1) to LE (xc=0)
    for (int i = 0; i <= half_pts; ++i) {
        const double beta = kPi * (static_cast<double>(i) / static_cast<double>(half_pts));
        const double xc = 0.5 * (1.0 + std::cos(beta));
        const double yt = (i == 0 || i == half_pts) ? 0.0 : naca_sym_half_thickness(xc, thickness_ratio);
        pts.push_back(transform_pt(xc, yt));
    }
    // Lower surface from just past LE to TE (xc=1)
    for (int i = 1; i <= half_pts; ++i) {
        const double beta = kPi * (static_cast<double>(i) / static_cast<double>(half_pts));
        const double xc = 0.5 * (1.0 - std::cos(beta));
        const double yt = (i == half_pts) ? 0.0 : -naca_sym_half_thickness(xc, thickness_ratio);
        pts.push_back(transform_pt(xc, yt));
    }
    // Close exact TE point
    pts.back() = pts.front();

    TColgp_Array1OfPnt arr(1, static_cast<Standard_Integer>(pts.size()));
    for (size_t i = 0; i < pts.size(); ++i) {
        arr.SetValue(static_cast<Standard_Integer>(i + 1), pts[i]);
    }

    GeomAPI_PointsToBSpline fit(arr, 3, 8, GeomAbs_C2, 1e-6);
    if (!fit.IsDone()) {
        throw std::runtime_error("GeomAPI_PointsToBSpline failed on airfoil section");
    }
    Handle(Geom_BSplineCurve) curve = fit.Curve();
    TopoDS_Edge edge = BRepBuilderAPI_MakeEdge(curve);
    BRepBuilderAPI_MakeWire wire_maker(edge);
    if (!wire_maker.IsDone()) {
        throw std::runtime_error("Failed to create closed airfoil station wire");
    }
    return wire_maker.Wire();
}

struct Vec3Key {
    int64_t x;
    int64_t y;
    int64_t z;
    bool operator==(const Vec3Key& o) const { return x == o.x && y == o.y && z == o.z; }
};

struct Vec3KeyHash {
    size_t operator()(const Vec3Key& k) const {
        size_t h = std::hash<int64_t>{}(k.x);
        h ^= std::hash<int64_t>{}(k.y) + 0x9e3779b97f4a7c15ULL + (h << 6) + (h >> 2);
        h ^= std::hash<int64_t>{}(k.z) + 0x9e3779b97f4a7c15ULL + (h << 6) + (h >> 2);
        return h;
    }
};

struct EdgeKey {
    uint32_t a;
    uint32_t b;
    bool operator==(const EdgeKey& o) const { return a == o.a && b == o.b; }
};

struct EdgeKeyHash {
    size_t operator()(const EdgeKey& k) const {
        return (static_cast<size_t>(k.a) << 32) ^ static_cast<size_t>(k.b);
    }
};

void write_u32_le(std::ostream& os, uint32_t v) {
    const char bytes[4] = {
        static_cast<char>(v & 0xFFu),
        static_cast<char>((v >> 8) & 0xFFu),
        static_cast<char>((v >> 16) & 0xFFu),
        static_cast<char>((v >> 24) & 0xFFu),
    };
    os.write(bytes, 4);
}

void write_f32_le(std::ostream& os, float v) {
    uint32_t bits = 0;
    std::memcpy(&bits, &v, sizeof(float));
    write_u32_le(os, bits);
}

struct ExportStats {
    uint32_t vertex_count = 0;
    uint32_t tri_count = 0;
    uint32_t sharp_edge_count = 0;
};

ExportStats export_vbm1(const TopoDS_Shape& shape, double lin_def, double ang_def, const std::string& mesh_out) {
    BRepMesh_IncrementalMesh mesher(shape, lin_def, Standard_False, ang_def, Standard_True);
    mesher.Perform();

    constexpr double kQuantScale = 1e9;
    std::unordered_map<Vec3Key, uint32_t, Vec3KeyHash> weld_map;
    std::vector<std::array<double, 3>> pos_f64;
    std::vector<std::array<double, 3>> norm_accum;
    std::vector<std::array<uint32_t, 3>> tris;

    auto get_or_add_vertex = [&](const gp_Pnt& p) -> uint32_t {
        const Vec3Key key{
            static_cast<int64_t>(std::llround(p.X() * kQuantScale)),
            static_cast<int64_t>(std::llround(p.Y() * kQuantScale)),
            static_cast<int64_t>(std::llround(p.Z() * kQuantScale)),
        };
        auto it = weld_map.find(key);
        if (it != weld_map.end()) return it->second;
        const uint32_t idx = static_cast<uint32_t>(pos_f64.size());
        weld_map.emplace(key, idx);
        pos_f64.push_back({p.X(), p.Y(), p.Z()});
        norm_accum.push_back({0.0, 0.0, 0.0});
        return idx;
    };

    for (TopExp_Explorer exp(shape, TopAbs_FACE); exp.More(); exp.Next()) {
        const TopoDS_Face face = TopoDS::Face(exp.Current());
        TopLoc_Location loc;
        Handle(Poly_Triangulation) tri_data = BRep_Tool::Triangulation(face, loc);
        if (tri_data.IsNull()) continue;

        const gp_Trsf trsf = loc.Transformation();
        const int nb_nodes = tri_data->NbNodes();
        std::vector<uint32_t> local_to_global(static_cast<size_t>(nb_nodes) + 1, 0);
        for (int i = 1; i <= nb_nodes; ++i) {
            gp_Pnt p = tri_data->Node(i);
            p.Transform(trsf);
            local_to_global[static_cast<size_t>(i)] = get_or_add_vertex(p);
        }

        const bool reversed = (face.Orientation() == TopAbs_REVERSED);
        const int nb_tris = tri_data->NbTriangles();
        for (int t = 1; t <= nb_tris; ++t) {
            int n1 = 0, n2 = 0, n3 = 0;
            tri_data->Triangle(t).Get(n1, n2, n3);
            if (reversed) std::swap(n2, n3);
            const uint32_t i1 = local_to_global[static_cast<size_t>(n1)];
            const uint32_t i2 = local_to_global[static_cast<size_t>(n2)];
            const uint32_t i3 = local_to_global[static_cast<size_t>(n3)];
            if (i1 == i2 || i2 == i3 || i3 == i1) continue;

            const auto& a = pos_f64[i1];
            const auto& b = pos_f64[i2];
            const auto& c = pos_f64[i3];
            const double ux = b[0] - a[0], uy = b[1] - a[1], uz = b[2] - a[2];
            const double vx = c[0] - a[0], vy = c[1] - a[1], vz = c[2] - a[2];
            const double nx = uy * vz - uz * vy;
            const double ny = uz * vx - ux * vz;
            const double nz = ux * vy - uy * vx;

            norm_accum[i1][0] += nx; norm_accum[i1][1] += ny; norm_accum[i1][2] += nz;
            norm_accum[i2][0] += nx; norm_accum[i2][1] += ny; norm_accum[i2][2] += nz;
            norm_accum[i3][0] += nx; norm_accum[i3][1] += ny; norm_accum[i3][2] += nz;

            tris.push_back({i1, i2, i3});
        }
    }

    // Extract sharp feature edge segments directly from OCCT topological edges.
    std::unordered_map<EdgeKey, bool, EdgeKeyHash> seen_edges;
    std::vector<std::array<uint32_t, 2>> sharp_edges;
    for (TopExp_Explorer exp(shape, TopAbs_EDGE); exp.More(); exp.Next()) {
        const TopoDS_Edge edge = TopoDS::Edge(exp.Current());
        if (BRep_Tool::Degenerated(edge)) continue;
        TopLoc_Location loc;
        Handle(Poly_Triangulation) tri_data;
        Handle(Poly_PolygonOnTriangulation) poly;
        BRep_Tool::PolygonOnTriangulation(edge, poly, tri_data, loc);
        if (poly.IsNull() || tri_data.IsNull()) continue;

        const gp_Trsf trsf = loc.Transformation();
        const TColStd_Array1OfInteger& nodes = poly->Nodes();
        for (int i = nodes.Lower(); i < nodes.Upper(); ++i) {
            gp_Pnt p1 = tri_data->Node(nodes.Value(i));
            gp_Pnt p2 = tri_data->Node(nodes.Value(i + 1));
            p1.Transform(trsf);
            p2.Transform(trsf);
            const uint32_t u = get_or_add_vertex(p1);
            const uint32_t v = get_or_add_vertex(p2);
            if (u == v) continue;
            const EdgeKey ek{std::min(u, v), std::max(u, v)};
            if (seen_edges.emplace(ek, true).second) {
                sharp_edges.push_back({ek.a, ek.b});
            }
        }
    }

    const uint32_t v_count = static_cast<uint32_t>(pos_f64.size());
    const uint32_t t_count = static_cast<uint32_t>(tris.size());
    const uint32_t e_count = static_cast<uint32_t>(sharp_edges.size());

    std::ofstream ofs(mesh_out, std::ios::binary);
    if (!ofs) throw std::runtime_error("Cannot open mesh output file: " + mesh_out);

    ofs.write("VBM1", 4);
    write_u32_le(ofs, 1u);
    write_u32_le(ofs, v_count);
    write_u32_le(ofs, t_count);
    write_u32_le(ofs, e_count);

    for (const auto& p : pos_f64) {
        write_f32_le(ofs, static_cast<float>(p[0]));
        write_f32_le(ofs, static_cast<float>(p[1]));
        write_f32_le(ofs, static_cast<float>(p[2]));
    }
    for (const auto& n : norm_accum) {
        const double len = std::sqrt(n[0] * n[0] + n[1] * n[1] + n[2] * n[2]);
        if (len > 1e-18) {
            write_f32_le(ofs, static_cast<float>(n[0] / len));
            write_f32_le(ofs, static_cast<float>(n[1] / len));
            write_f32_le(ofs, static_cast<float>(n[2] / len));
        } else {
            write_f32_le(ofs, 0.0f);
            write_f32_le(ofs, 0.0f);
            write_f32_le(ofs, 1.0f);
        }
    }
    for (const auto& tri : tris) {
        write_u32_le(ofs, tri[0]);
        write_u32_le(ofs, tri[1]);
        write_u32_le(ofs, tri[2]);
    }
    for (const auto& e : sharp_edges) {
        write_u32_le(ofs, e[0]);
        write_u32_le(ofs, e[1]);
    }

    return ExportStats{v_count, t_count, e_count};
}

} // namespace

int main(int argc, char** argv) {
    try {
        std::string input_path, step_out, mesh_out, meta_out;
        for (int i = 1; i + 1 < argc; ++i) {
            std::string arg = argv[i];
            if (arg == "--input") input_path = argv[++i];
            else if (arg == "--step-out") step_out = argv[++i];
            else if (arg == "--mesh-out") mesh_out = argv[++i];
            else if (arg == "--meta-out") meta_out = argv[++i];
        }
        if (input_path.empty() || step_out.empty() || mesh_out.empty() || meta_out.empty()) {
            std::cerr << "Usage: vortra-brep --input spec.json --step-out out.step --mesh-out out.vbm --meta-out out.json\n";
            return 2;
        }

        const WingSpec spec = parse_spec(read_file_text(input_path));
        const double half_span = 0.5 * spec.span_m;
        const double z_tip = half_span * std::tan(spec.dihedral_deg * (kPi / 180.0));

        // Left tip -> root -> right tip smooth NURBS loft
        const TopoDS_Wire w_left = make_airfoil_wire(
            -half_span, spec.tip_chord_m, spec.sweep_m, z_tip, spec.twist_deg, spec.thickness_ratio);
        const TopoDS_Wire w_root = make_airfoil_wire(
            0.0, spec.root_chord_m, 0.0, 0.0, 0.0, spec.thickness_ratio);
        const TopoDS_Wire w_right = make_airfoil_wire(
            half_span, spec.tip_chord_m, spec.sweep_m, z_tip, spec.twist_deg, spec.thickness_ratio);

        // Ruled = Standard_True guarantees clean planar trapezoidal loft segments without dihedral overshoot.
        BRepOffsetAPI_ThruSections loft(Standard_True, Standard_True, 1e-6);
        loft.AddWire(w_left);
        loft.AddWire(w_root);
        loft.AddWire(w_right);
        loft.Build();
        if (!loft.IsDone()) {
            throw std::runtime_error("BRepOffsetAPI_ThruSections loft failed");
        }

        ShapeFix_Shape fixer(loft.Shape());
        fixer.Perform();
        const TopoDS_Shape solid = fixer.Shape();

        const bool solid_valid = BRepCheck_Analyzer(solid).IsValid() == Standard_True;

        // Exact f64 surface area, volume, and bounding box
        GProp_GProps sprops;
        BRepGProp::SurfaceProperties(solid, sprops);
        const double area_m2 = sprops.Mass();

        GProp_GProps vprops;
        BRepGProp::VolumeProperties(solid, vprops);
        const double volume_m3 = std::abs(vprops.Mass());

        Bnd_Box bbox;
        BRepBndLib::AddOptimal(solid, bbox);
        double xmin = 0, ymin = 0, zmin = 0, xmax = 0, ymax = 0, zmax = 0;
        bbox.Get(xmin, ymin, zmin, xmax, ymax, zmax);

        // Export NURBS STEP
        STEPControl_Writer writer;
        writer.Transfer(solid, STEPControl_AsIs);
        if (writer.Write(step_out.c_str()) != IFSelect_RetDone) {
            throw std::runtime_error("STEPControl_Writer failed writing STEP file");
        }

        // Export indexed VBM1 mesh
        const ExportStats stats = export_vbm1(
            solid, spec.linear_deflection_m, spec.angular_deflection_rad, mesh_out);

        std::ofstream mfs(meta_out, std::ios::binary);
        if (!mfs) throw std::runtime_error("Cannot open meta output file: " + meta_out);
        mfs << std::setprecision(15)
            << "{\n"
            << "  \"occt_version\": \"" << OCC_VERSION_COMPLETE << "\",\n"
            << "  \"fillet_state\": \"SKIPPED_SMOKE\",\n"
            << "  \"area_m2\": " << area_m2 << ",\n"
            << "  \"volume_m3\": " << volume_m3 << ",\n"
            << "  \"bbox_min\": [" << xmin << ", " << ymin << ", " << zmin << "],\n"
            << "  \"bbox_max\": [" << xmax << ", " << ymax << ", " << zmax << "],\n"
            << "  \"vertex_count\": " << stats.vertex_count << ",\n"
            << "  \"tri_count\": " << stats.tri_count << ",\n"
            << "  \"sharp_edge_count\": " << stats.sharp_edge_count << ",\n"
            << "  \"solid_valid\": " << (solid_valid ? "true" : "false") << "\n"
            << "}\n";

        return 0;
    } catch (const Standard_Failure& ex) {
        std::cerr << "OCCT error: " << ex.GetMessageString() << "\n";
        return 1;
    } catch (const std::exception& ex) {
        std::cerr << "Error: " << ex.what() << "\n";
        return 1;
    }
}
