cmake_minimum_required(VERSION 3.20)
project(vortra-brep LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

# Locate headless OpenCASCADE SDK (OCCT V8_0_2 recommended)
if(DEFINED ENV{OpenCASCADE_DIR} AND NOT DEFINED OpenCASCADE_DIR)
    set(OpenCASCADE_DIR "$ENV{OpenCASCADE_DIR}")
endif()

find_package(OpenCASCADE REQUIRED)
message(STATUS "Found OpenCASCADE ${OpenCASCADE_VERSION} at ${OpenCASCADE_DIR}")

# Strictly headless geometry + STEP toolkits ONLY.
# Explicitly EXCLUDES TKV3d, TKService, FreeImage, FFmpeg, Tcl/Tk, etc.
set(VORTRA_OCCT_HEADLESS_LIBS
    TKernel
    TKMath
    TKG2d
    TKG3d
    TKGeomBase
    TKBRep
    TKGeomAlgo
    TKTopAlgo
    TKShHealing
    TKPrim
    TKBO
    TKBool
    TKFillet
    TKOffset
    TKMesh
    TKXSBase
    TKDE
    TKDESTEP
)

# Filter to libraries that exist as targets in this OCCT release layout
set(VORTRA_OCCT_LINK_LIBS "")
foreach(lib IN LISTS VORTRA_OCCT_HEADLESS_LIBS)
    if(TARGET ${lib})
        list(APPEND VORTRA_OCCT_LINK_LIBS ${lib})
    else()
        message(STATUS "Skipping absent OCCT target: ${lib}")
    endif()
endforeach()

add_executable(vortra-brep src/main.cpp)
target_include_directories(vortra-brep PRIVATE ${OpenCASCADE_INCLUDE_DIR})
target_link_libraries(vortra-brep PRIVATE ${VORTRA_OCCT_LINK_LIBS})

if(MSVC)
    target_compile_options(vortra-brep PRIVATE /O2 /W3 /EHsc /utf-8)
    target_compile_definitions(vortra-brep PRIVATE NOMINMAX _USE_MATH_DEFINES)
endif()
