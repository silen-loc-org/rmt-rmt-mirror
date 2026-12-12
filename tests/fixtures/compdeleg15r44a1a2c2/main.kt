// A companion object's `Delegates.observable` property, Int only. Row 15r44a1a2c2.
import kotlin.properties.Delegates

class Holder {
    companion object {
        var y: Int by Delegates.observable(3) { p, o, n -> println("${p.name} $o->$n") }
    }
}

fun main() {
    Holder.y = 4
    println("${Holder.y}")
}
