// A `var` delegated to `Delegates.observable` or `vetoable` whose value is a `Boolean`, `Long`, `Char`,
// `Double`, `Float` or a primitive array (`IntArray`, passed in through the constructor). Row 15r44a1a2b.
import kotlin.properties.Delegates

class Flags {
    var on: Boolean by Delegates.observable(false) { p, old, new ->
        println("${p.name}: $old -> $new")
    }
    var ok: Boolean by Delegates.vetoable(true) { _, _, new -> new }
}

class Nums {
    var big: Long by Delegates.observable(5L) { _, old, new -> println("big $old $new") }
    var ch: Char by Delegates.observable('a') { _, old, new -> println("ch $old $new") }
    var d: Double by Delegates.vetoable(1.5) { _, _, new -> new > 0.0 }
    var f: Float by Delegates.observable(2.5f) { _, old, new -> println("f $old $new") }
}

class Arrs(start: IntArray) {
    var xs: IntArray by Delegates.observable(start) { _, old, new ->
        println("xs ${old.size} ${new.size}")
    }
}

fun main() {
    val f = Flags()
    f.on = true
    f.on = false
    f.ok = false
    f.ok = true
    println("${f.on} ${f.ok}")
    val n = Nums()
    n.big = 7L
    n.ch = 'z'
    n.d = -1.0
    n.d = 3.25
    n.f = 4.5f
    println("${n.big} ${n.ch} ${n.d} ${n.f}")
    val a = Arrs(intArrayOf(1, 2))
    a.xs = intArrayOf(3, 4, 5)
    println(a.xs.size)
}
