// `val` and `var` delegated to `Delegates.observable` in an `object` (row 15r44a1a2d2b1).
import kotlin.properties.Delegates

object Singleton {
    val m: Int by Delegates.observable(1) { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }
    var v: Int by Delegates.observable(2) { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }
}

fun main() {
    println(Singleton.m)
    Singleton.v = 4
    println(Singleton.v)
}
