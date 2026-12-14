// Row 15r44a1a2d1a1a: increments of a `Delegates` top-level `var` from its own facade (a public and a private one,
// `invokestatic getX`/`setX`) and of a public one from a class of the same file (`MainKt.getCount`/`setCount`).
import kotlin.properties.Delegates

var count: Int by Delegates.observable(0) { _, o, n -> println("$o->$n") }
private var hidden: Int by Delegates.observable(5) { _, o, n -> println("hidden $o->$n") }

fun bump() {
    count++
}

fun pre(): Int = ++count

fun post(): Int = count++

fun add() {
    count += 2
}

fun dec() {
    count--
}

fun tick(): Int {
    hidden++
    return hidden
}

class Holder {
    fun bump() {
        count++
    }

    fun pre(): Int = ++count

    fun post(): Int = count++

    fun add() {
        count += 2
    }

    fun dec() {
        count--
    }
}

fun main() {
    bump()
    println(pre())
    println(post())
    add()
    dec()
    println(tick())
    val h = Holder()
    h.bump()
    println(h.pre())
    println(h.post())
    h.add()
    h.dec()
    println(h.post())
}
