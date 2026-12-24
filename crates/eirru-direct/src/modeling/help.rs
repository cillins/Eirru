//! Concise, queryable help shared by the human flags and the agent catalog.
use super::Operation;

impl Operation {
    pub fn returns(&self) -> &'static str {
        match self.name {
            "curve" | "offset" | "opening" => "points",
            "array_along" | "array_grid" | "array_radial" | "scatter" => "poses or template copies",
            "mirror" => "local parts",
            "bevel" => "outline or local geometry",
            "taper" | "bend" | "transform" | "align" | "place_on" => "modified copy",
            "bounds" => "min, max, center and size",
            "asset" => "eirru.asset/1",
            "instance" => "instance with embedded asset",
            "scene" => "director.scene/0.3 or director.animation/0.3",
            _ => "local part",
        }
    }

    pub fn parameter_help(&self, key: &str) -> &'static str {
        match (self.name, key) {
            ("opening", "center") => "[u,v], defaults to [0,height/2]",
            ("opening", "shape") => {
                "rect (default) or arch uses width and height, circle uses radius"
            }
            ("opening", "sides") => "Circle resolution, multiple of 4 in 8..128 (default 48)",
            ("revolve", "profile") => "Pairs [radius, axial position] in perimeter order",
            ("revolve", "sides") => "3..64 (default 32)",
            ("revolve", "closed") => "Close a hollow profile instead of capping to the axis",
            ("loft", "profile") => "rect (default) or ellipse",
            ("box", "profile") => "cylinder, narrow_top, narrow_base, leaf or sphere",
            ("extrude", "axis") => "z (XY, default), y (XZ), x (YZ)",
            ("mirror" | "bend", "axis") => "x (default), y or z",
            ("array_along", "spacing") => "Positive arc length, use instead of count",
            ("array_along", "count") => "1..4096, use instead of spacing",
            ("offset", "path") | ("curve", "points") => {
                "List of 2D or 3D points, repeat the first point for a loop"
            }
            ("scatter", "size") => "Positive [width,depth] in XZ",
            ("scatter", "seed") => "Integer for reproducible placement (default 0)",
            ("bevel", "obj") => "2D outline, plain local box or list of plain boxes",
            ("bevel", "segments") => "1 for flat chamfer (default), up to 16 for a round corner",
            ("bevel", "width") => "Positive edge trim or rounding radius",
            ("bend", "segments") => "2..128 (default 24), under 90 degrees per segment",
            ("bend" | "taper", "obj") => "Local part, group or asset before instancing",
            ("round_box", "radius") => "Positive, at most half the shortest edge",
            ("asset", "id") => "1..80 ASCII letters, digits, - or _",
            (_, "id") => "Nonempty identifier, unique within its group",
            (_, "label") => "Display name",
            (_, "tint") => "Linear RGB [r,g,b], channels in 0..1",
            (_, "tone") => "Linear gray in 0..1 for clay appearance",
            (_, "detail") => "core (default), action or decor",
            (_, "profile") => "Diameter or [width,height] in metres",
            (_, "sections") => {
                "2..512 rows of [position,width,depth] or [position,width,depth,du,dv]"
            }
            (_, "sides") => "3..64 (default 16), round sections only",
            (_, "smooth") => "Smooth normals (default true)",
            (_, "closed") => "Connect the ends (default false)",
            (_, "path") => "List of [x,y,z] points",
            (_, "up") => "Initial up direction [x,y,z] (default 0,1,0)",
            (_, "axis") => "x, y (default) or z",
            (_, "about") => "Coordinate of the mirror plane (default 0)",
            (_, "template") => "Part, group, asset or instance. Omit for {at,yaw_deg} poses",
            (_, "prefix") => "Prefix for copied IDs",
            (_, "obj") => "Part, instance or other supported object, e.g. @part.json",
            (_, "parts") => "Local part or nested lists of parts",
            (_, "surface") => "Height, terrain, flat box, mesh, section surface or instance",
            (_, "part") => "ID of the supporting part inside an instance",
            (_, "gap") => "Signed clearance in metres (default 0)",
            (_, "outline") => "[width,height] from the baseline, or a 2D polygon",
            (_, "openings") => "One 2D cut contour or an array of contours",
            (_, "depth") => "Positive extrusion thickness",
            (_, "radius") => "Positive radius in metres",
            (_, "width" | "height" | "diameter") => "Positive full dimension in metres",
            (_, "steps") => "Samples per curve span (default 8), at most 4096 output points",
            (_, "distance") => "Signed lateral distance, positive toward +X when traveling +Z",
            (_, "miter_limit") => "Maximum corner extension ratio, at least 1 (default 4)",
            (_, "center" | "pivot" | "at" | "translate") => "[x,y,z] in metres (default 0,0,0)",
            (_, "start" | "end") => "[x,y,z] endpoint in metres",
            (_, "size") => "Positive full dimensions [x,y,z]",
            (_, "rotation_deg") => "[pitch,yaw,roll] applied in Z,X,Y order",
            (_, "yaw_deg" | "yaw_offset" | "start_deg") => {
                "Degrees around Y from +Z toward +X (default 0)"
            }
            (_, "scale") => "Positive uniform scale (default 1)",
            (_, "target") => "Geometry to measure for alignment",
            (_, "side") => "center (default), left, right, bottom, top, back or front",
            (_, "axes") => "Center along selected axes, e.g. xz (default xyz)",
            (_, "outside") => "Place against an outside face (default false)",
            (_, "rows" | "columns" | "count" | "layers") => {
                "Positive integer, at most 4096 total placements"
            }
            (_, "spacing") => "[dx,dz] or [dx,dy,dz] for multiple layers",
            (_, "sweep_deg") => {
                "Signed arc up to 360 degrees (default 360, full rings omit the seam)"
            }
            (_, "facing") => "out (default), in, tangent or fixed",
            (_, "min_distance") => "Minimum XZ distance between origins",
            (_, "yaw_range") => "Yaw interval [min,max] in degrees (default 0,360)",
            (_, "segments") => "1..16 subdivisions per corner (default 3)",
            (_, "factor") => "Positive end scale or pair of transverse scales",
            (_, "angle_deg") => "Signed bend under 360 degrees",
            (_, "toward") => "Bend direction x, y (default) or z, distinct from axis",
            (_, "asset") => "Embedded eirru.asset/1 object",
            (_, "anchor") => "Name of the asset anchor placed at --at",
            (_, "anchors") => "Object mapping names to {position,yaw_deg}",
            (_, "parameters") => "Object of string, numeric or boolean parameters",
            (_, "tags") => "JSON array of strings",
            (_, "version" | "revision") => "Integer (default 1)",
            (_, "items") => "One or more parts, assets, instances or scene objects. Lists may nest",
            (_, "camera") => "{eye,target,up,fov_y_deg,near,far}, auto-fit if omitted",
            (_, "output") => "{width,height,pass}, default 1280×720 clay",
            (_, "seed") => "Unsigned scene seed (default 42)",
            (_, "timeline") => {
                "Animation timeline with fps and duration_s, selects director.animation/0.3"
            }
            (_, "terrain") => "Terrain profile for an animated scene",
            _ => "JSON value",
        }
    }
}
