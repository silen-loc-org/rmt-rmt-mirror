// A `private` top-level `var` delegated to `Delegates.observable` and `vetoable`, read and written from a class of the
// same file: the accessors are private static methods of the facade, reached from the class through `access$getX` and
// `access$setX`. Row 15r44a1a2d1a.
import kotlin.properties.Delegates

private var count: Int by Delegates.observable(0) { _, o, n -> println("$o->$n") }
private var label: String by Delegates.vetoable("a") { _, _, new -> new.length < 4 }

class Holder {
    fun bump() {
        count = 4
    }

    fun inc() {
        count = count + 1
    }

    fun read(): Int = count

    fun relabel(s: String) {
        label = s
    }
}

fun main() {
    val h = Holder()
    h.bump()
    h.inc()
    h.relabel("bb")
    h.relabel("long")
    println("${h.read()} $label")
}
