// Sweep of row 15r44a1a2f: array literals as initial values of Delegates properties (observable, vetoable).
import kotlin.properties.Delegates

class Holder {
    var xs: IntArray by Delegates.observable(intArrayOf(1, 2)) { _, _, _ -> }
    var ys: IntArray by Delegates.vetoable(intArrayOf(3)) { _, _, new -> new.size > 0 }
}

class Other {
    var names: Array<String> by Delegates.observable(arrayOf("a")) { p, old, new ->
        println("${p.name} ${old.size} ${new.size}")
    }
    var zs: LongArray by Delegates.vetoable(longArrayOf(4L, 5L)) { _, _, new -> new.size > 0 }
}

class Sized {
    var buf: IntArray by Delegates.observable(IntArray(3)) { _, old, new -> println("${old.size} ${new.size}") }
    var empty: Array<String> by Delegates.observable(emptyArray()) { _, _, _ -> }
}

fun make(): IntArray = intArrayOf(9)

class Called {
    var c: IntArray by Delegates.observable(make()) { _, _, _ -> }
}

var top: IntArray by Delegates.observable(intArrayOf(7, 8)) { _, old, new -> println("${old.size} ${new.size}") }
var topv: IntArray by Delegates.vetoable(intArrayOf(2)) { _, _, new -> new.size > 0 }

fun main() {
    val h = Holder()
    h.xs = intArrayOf(5)
    h.ys = intArrayOf(6, 7)
    println("${h.xs.size} ${h.ys.size}")
    val o = Other()
    o.names = arrayOf("b", "c")
    o.zs = longArrayOf(1L)
    println("${o.names.size} ${o.zs.size}")
    val s = Sized()
    s.buf = IntArray(2)
    println("${s.buf.size} ${s.empty.size} ${Called().c.size}")
    top = intArrayOf(1)
    println(top.size)
    topv = intArrayOf(3, 3)
    println(topv.size)
}
