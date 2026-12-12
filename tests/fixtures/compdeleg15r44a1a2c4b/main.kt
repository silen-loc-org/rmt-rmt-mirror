// A companion's `Delegates` properties of other reference and primitive types: a `String` `observable`,
// a `Long` `vetoable` and a `Boolean` `vetoable`. Row 15r44a1a2c4.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var t: String by Delegates.observable("t") { _, o, n -> println("t $o->$n") }
        var l: Long by Delegates.vetoable(5L) { _, _, n -> n >= 0L }
        var f: Boolean by Delegates.vetoable(false) { _, _, n -> !n || true }
    }
}

fun main() {
    Holder.t = "x"
    Holder.l = 7L
    Holder.l = -1L
    Holder.f = true
    println("${Holder.t} ${Holder.l} ${Holder.f}")
}
