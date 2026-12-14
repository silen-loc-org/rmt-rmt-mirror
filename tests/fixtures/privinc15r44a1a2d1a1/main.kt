// Row 15r44a1a2d1a1: an increment (`count++`, `++count`, `count += 2`, `count--`) of a `private` top-level `Delegates`
// property from a class of the same file, as statements and as values. The facade's `access$getCount` and
// `access$setCount` are called.
import kotlin.properties.Delegates

private var count: Int by Delegates.observable(0) { _, o, n -> println("$o->$n") }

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
    val h = Holder()
    h.bump()
    println(h.pre())
    println(h.post())
    h.add()
    h.dec()
    println(h.post())
}
