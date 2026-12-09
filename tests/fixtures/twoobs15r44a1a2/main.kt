// Two `observable` properties in one class, the second one with a constructor parameter as its initial
// value (each property's copy and marker are numbered on its own). Row 15r44a1a2.
import kotlin.properties.Delegates

class Pair2(start: Int) {
    var a: Int by Delegates.observable(start) { prop, old, new ->
        println("${prop.name} $old -> $new")
    }
    var name: String by Delegates.observable("x") { prop, old, new ->
        println("${prop.name} $old -> $new")
    }
    fun total(): Int = a + name.length
}

fun main() {
    val p = Pair2(2)
    p.a = 9
    p.name = "yes"
    println(p.total())
}
