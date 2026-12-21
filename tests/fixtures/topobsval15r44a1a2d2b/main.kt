// A top-level `val` delegated to `Delegates.observable` or `vetoable`, top-level and extension, with a nullable
// receiver and a `String?` value (row 15r44a1a2d2b). A `val` has a getter only; its observers never run.
import kotlin.properties.Delegates

val top: Int by Delegates.observable(7) { p, old, new -> println("${p.name}: $old->$new") }
val guarded: Int by Delegates.vetoable(1) { _, old, new -> new > old }
val Int.ext: Int by Delegates.observable(0) { p, old, new -> println("${p.name} $old $new") }
val String?.label: String by Delegates.observable("none") { p, old, new -> println("${p.name} $old $new") }
val nullable: String? by Delegates.observable(null) { p, old, new -> println("${p.name} $old $new") }
private val Int.hidden: Int by Delegates.observable(3) { _, old, new -> println("hidden $old $new") }

class Holder {
    fun bump(): Int = 9.hidden + 1
}

fun main() {
    println(top)
    println(guarded)
    println(3.ext)
    val s: String? = null
    println(s.label)
    println(nullable)
    println(Holder().bump())
}
