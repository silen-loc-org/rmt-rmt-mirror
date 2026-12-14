// Row 15r44a1a2d1a1a: increments of `Delegates` top-level `var`s from their own facade (public and private) and of a
// public one from classes of the same file, as statements and values, `-=`, from a method, an inner class and a lambda.
import kotlin.properties.Delegates

var total: Long by Delegates.observable(0L) { _, o, n -> println("total $o->$n") }
private var secret: Int by Delegates.vetoable(1) { _, o, n -> n >= 0 || o < 0 }

fun ping(): Int {
    secret++
    secret += 3
    return --secret
}

class Meter {
    fun up(): Long {
        total++
        return total
    }

    fun drop(): Long = total--

    fun pinch(): Long {
        total -= 2
        return ++total
    }

    inner class Inside {
        fun more(): Long {
            total += 10
            return total
        }
    }

    fun later(): () -> Long = {
        total++
        total
    }
}

fun main() {
    println(ping())
    val m = Meter()
    println(m.up())
    println(m.drop())
    println(m.pinch())
    println(m.Inside().more())
    println(m.later()())
    total++
    println(total)
}
