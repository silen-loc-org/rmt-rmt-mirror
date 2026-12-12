// A companion object's `Delegates.vetoable` property, String, with a lambda that only returns the check.
// Row 15r44a1a2c4.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var s: String by Delegates.vetoable("a") { _, _, n -> n.length < 5 }
    }
}

fun main() {
    Holder.s = "bb"
    Holder.s = "too long"
    println("${Holder.s}")
}
