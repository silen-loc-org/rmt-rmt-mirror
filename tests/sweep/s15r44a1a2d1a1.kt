// Row 15r44a1a2d1a1: increments of a `private` `Delegates` property from classes of the same file, as statements
// and values, prefix and postfix, `+=` and `-=`, from a method, an inner class and a lambda; a `String?` one
// is only read.
import kotlin.properties.Delegates

private var count: Int by Delegates.observable(0) { _, o, n -> println("count $o->$n") }
private var maybe: String? by Delegates.observable(null) { _, old, new -> println("maybe $old $new") }

class Counter(private val step: Int) {
    fun bump() {
        count++
    }

    fun twice(): Int {
        count += step
        return ++count
    }

    fun took(): Int = count--

    fun dec() {
        count -= 1
    }

    fun show(): String = "$count ${maybe ?: "none"}"

    inner class Peek {
        fun up(): Int {
            count++
            return count
        }
    }

    fun later(): () -> Int = {
        count++
        count
    }
}

fun main() {
    val c = Counter(3)
    c.bump()
    println(c.twice())
    println(c.took())
    c.dec()
    println(c.Peek().up())
    println(c.later()())
    maybe = "x"
    println(c.show())
}
