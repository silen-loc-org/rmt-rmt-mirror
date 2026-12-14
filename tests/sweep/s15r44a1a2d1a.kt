// Row 15r44a1a2d1a: a `private` top-level `var` delegated to `Delegates.observable` and `vetoable`, read and written
// from a class of the same file (`access$getX` and `access$setX` of the facade), with a
// `String` and a `String?` value, and a read inside a nested class and a lambda.
import kotlin.properties.Delegates

private var count: Int by Delegates.observable(0) { _, o, n -> println("$o->$n") }
private var label: String by Delegates.vetoable("a") { _, _, new -> new.length < 4 }
private var maybe: String? by Delegates.observable(null) { _, old, new -> println("maybe $old $new") }

class Counter(private val step: Int) {
    fun bump() {
        count = count + step
    }

    fun clear() {
        maybe = null
        maybe = "set"
    }

    fun relabel(s: String) {
        label = s
    }

    fun show(): String = "$count $label ${maybe ?: "none"}"

    inner class Peek {
        fun value(): Int = count
    }

    fun later(): () -> Int = { count * 10 }
}

fun main() {
    val c = Counter(2)
    c.bump()
    c.relabel("bb")
    c.relabel("long")
    c.clear()
    println(c.Peek().value())
    println(c.later()())
    println(c.show())
}
