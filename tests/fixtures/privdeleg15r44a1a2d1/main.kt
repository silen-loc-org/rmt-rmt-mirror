// A `private` top-level `var` delegated to `Delegates.observable` and `vetoable`, read and written from functions in
// the same file: the accessors are private static methods, and the delegate field is private too. Row 15r44a1a2d1.
import kotlin.properties.Delegates

private var count: Int by Delegates.observable(0) { _, o, n -> println("$o->$n") }
private var label: String by Delegates.vetoable("a") { _, _, new -> new.length < 4 }

fun bump() {
    count = 3
}

fun relabel(s: String) {
    label = s
}

fun main() {
    bump()
    relabel("bb")
    relabel("long")
    println("$count $label")
}
