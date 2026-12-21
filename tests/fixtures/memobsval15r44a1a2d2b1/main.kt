// A `val` delegated to `Delegates.observable` on a class member (row 15r44a1a2d2b1). The copy is
// `Holder$special$$inlined$observable$1`, and the getter calls `getValue` only.
import kotlin.properties.Delegates

class Holder {
    val m: Int by Delegates.observable(1) { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }
}

fun main() {
    val h = Holder()
    println(h.m)
}
