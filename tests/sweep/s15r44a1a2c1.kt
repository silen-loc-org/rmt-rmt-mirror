// An object with a `Delegates` property and another inline call (`let`): kotlinc maps the `let` in the
// object's `SourceDebugExtension` and leaves out the copied `Delegates` lines. Row 15r44a1a2c1.
import kotlin.properties.Delegates

object Config {
    var level: Int by Delegates.observable(1) { p, o, n -> println("${p.name} $o->$n") }
    fun twice(x: Int): Int = x.let { it * 2 }
}

fun main() {
    Config.level = 2
    println("${Config.level} ${Config.twice(3)}")
}
