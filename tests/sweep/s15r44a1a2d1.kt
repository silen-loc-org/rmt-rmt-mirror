// Row 15r44a1a2d1: a `private` top-level `var` delegated to `Delegates.observable` and `vetoable`, read and written
// from functions of the same file, with a `String`, an `Int` and a `String?` value.
import kotlin.properties.Delegates

private var count: Int by Delegates.observable(0) { _, o, n -> println("$o->$n") }
private var label: String by Delegates.vetoable("a") { _, _, new -> new.length < 4 }
private var maybe: String? by Delegates.observable(null) { _, old, new -> println("maybe $old $new") }

fun bump(by: Int) {
    count = count + by
}

fun relabel(s: String) {
    label = s
}

fun clear() {
    maybe = null
    maybe = "set"
}

fun summary(): String = "$count $label ${maybe ?: "none"}"

fun main() {
    bump(2)
    bump(3)
    relabel("bb")
    relabel("long")
    clear()
    println(count)
    println(label)
    println(summary())
}
