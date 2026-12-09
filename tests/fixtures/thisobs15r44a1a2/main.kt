// An `observable` whose lambda reads `this` of its class (the copy keeps it in `this$0`), next to one that
// captures nothing. Row 15r44a1a2.
import kotlin.properties.Delegates

class Thermostat {
    var target: Int = 20
    var limit: Int by Delegates.observable(5) { prop, old, new ->
        println("self ${this.target} ${prop.name}: $old -> $new")
    }
    var plain: Int by Delegates.observable(1) { prop, old, new ->
        println("plain ${prop.name}: $old -> $new")
    }
}

fun main() {
    val th = Thermostat()
    th.limit = 7
    th.plain = 2
    println(th.limit)
}
