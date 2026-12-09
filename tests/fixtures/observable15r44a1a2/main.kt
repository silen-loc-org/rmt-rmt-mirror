// A `var` delegated to `Delegates.observable` in a class, with a lambda that captures nothing. Row 15r44a1a2.
import kotlin.properties.Delegates

class Thermostat {
    var target: Int by Delegates.observable(20) { prop, old, new ->
        println("${prop.name}: $old -> $new")
    }
}

fun main() {
    val th = Thermostat()
    th.target = 22
    th.target = 22
    th.target = 25
    println(th.target)
}
