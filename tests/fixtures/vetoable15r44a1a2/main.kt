// A `var` delegated to `Delegates.vetoable` in a class: an `Int` and a `String`, whose lambda ignores its
// first two parameters (`_`). Row 15r44a1a2.
import kotlin.properties.Delegates

class Limits {
    var limit: Int by Delegates.vetoable(50) { _, _, new -> new <= 90 }
    var label: String by Delegates.vetoable("ok") { _, _, new -> new.length < 5 }
}

fun main() {
    val l = Limits()
    l.limit = 80
    l.limit = 120
    println(l.limit)
    l.label = "fine"
    l.label = "too long"
    println(l.label)
}
