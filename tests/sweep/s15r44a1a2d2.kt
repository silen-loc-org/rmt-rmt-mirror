import kotlin.properties.Delegates

var Int.twice: Int by Delegates.observable(0) { p, old, new -> println("${p.name}: $old->$new") }
var String.guarded: Int by Delegates.vetoable(1) { _, old, new -> new > old }
var String?.label: String by Delegates.observable("none") { p, old, new -> println("${p.name} $old $new") }
private var Int.hidden: Int by Delegates.observable(0) { _, old, new -> println("hidden $old $new") }

class Holder {
    fun bump(): Int {
        9.hidden = 4
        return 1.hidden
    }
}

fun main() {
    3.twice = 5
    println(4.twice)
    "a".guarded = 3
    println("b".guarded)
    println("x".guarded)
    val s: String? = null
    s.label = "x"
    println(s.label)
    println(Holder().bump())
}
