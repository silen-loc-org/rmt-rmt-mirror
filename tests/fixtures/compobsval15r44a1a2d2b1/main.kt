// `val` delegated to `Delegates.observable` in a companion object (row 15r44a1a2d2b1).
import kotlin.properties.Delegates

class Outer {
    companion object {
        val m: Int by Delegates.observable(1) { prop, old, new ->
            println("${prop.name}: $old -> $new")
        }
    }
}

fun main() {
    println(Outer.m)
}
