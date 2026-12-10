// Rows 15r44a1a2b to 15r44a1a2e: `Delegates.observable` and `vetoable` of a `Boolean`, `Long`, `Char`, `Double`,
// `Float` and an `IntArray` in a class, of a `Long` in an `object`, of an `Int` and a `Boolean` at top level, and
// `observable(null)` of a `String?`. The lambdas read `this`, ignore parameters and print.
import kotlin.properties.Delegates

class Gate(start: Boolean) {
    var open: Boolean by Delegates.observable(start) { p, old, new ->
        println("${p.name}: $old -> $new (limit ${this.limit})")
    }
    var limit: Long = 10L
    var ratio: Double by Delegates.vetoable(0.5) { _, _, new -> new >= 0.0 && new <= 1.0 }
    var grade: Char by Delegates.observable('c') { _, _, new -> println("grade $new") }
    var scale: Float by Delegates.vetoable(1.25f) { _, old, new -> new >= old }
    var buf: IntArray by Delegates.observable(IntArray(0)) { _, old, new ->
        println("buf ${old.size} -> ${new.size}")
    }
    var note: String? by Delegates.observable(null) { _, old, new -> println("note $old -> $new") }
    fun summary(): String = "$open $limit $ratio $grade $scale ${buf.size} $note"
}

object Clock {
    var ticks: Long by Delegates.observable(100L) { _, old, new -> println("ticks $old $new") }
    var armed: Boolean by Delegates.vetoable(false) { _, _, new -> new }
}

var counter: Int by Delegates.observable(0) { _, old, new -> println("counter $old -> $new") }
var enabled: Boolean by Delegates.vetoable(true) { _, _, new -> new || counter < 3 }

class Named {
    var label: String? by Delegates.observable(null) { _, old, new -> println("label $old -> $new") }
}

fun main() {
    val g = Gate(false)
    g.open = true
    g.open = true
    g.limit = 20L
    g.open = false
    g.ratio = 0.75
    g.ratio = 4.0
    g.grade = 'a'
    g.scale = 2.0f
    g.scale = 1.0f
    g.buf = intArrayOf(7, 8, 9)
    g.note = "hi"
    println(g.summary())
    Clock.ticks = 250L
    Clock.armed = true
    Clock.armed = false
    println("${Clock.ticks} ${Clock.armed}")
    counter = 2
    enabled = false
    counter = 5
    enabled = false
    println("$counter $enabled")
    val n = Named()
    n.label = "x"
    n.label = null
    println(n.label)
}
