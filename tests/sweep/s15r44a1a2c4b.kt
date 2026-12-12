// A companion's `Delegates` properties of other types, read and written from `main`: a `String` `observable`,
// a nullable `String?` `observable`, a `Long` `vetoable` and a `Boolean` `vetoable`. Row 15r44a1a2c4.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var t: String by Delegates.observable("t") { _, o, n -> println("t $o->$n") }
        var u: String? by Delegates.observable(null) { _, o, n -> println("u $o->$n") }
        var l: Long by Delegates.vetoable(5L) { _, _, n -> n >= 0L }
        var f: Boolean by Delegates.vetoable(false) { _, _, n -> !n || true }
    }
}

fun main() {
    Holder.t = "x"
    Holder.u = "y"
    Holder.l = 7L
    Holder.l = -1L
    Holder.f = true
    println("${Holder.t} ${Holder.u} ${Holder.l} ${Holder.f}")
}
