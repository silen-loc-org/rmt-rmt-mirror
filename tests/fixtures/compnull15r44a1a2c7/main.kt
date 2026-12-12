// A companion's `Delegates.observable` `String?` property: kotlinc marks the property type nullable in the
// metadata. Row 15r44a1a2c7.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var u: String? by Delegates.observable(null) { _, o, n -> println("u $o->$n") }
    }
}

fun main() {
    Holder.u = "y"
    println("${Holder.u}")
}
