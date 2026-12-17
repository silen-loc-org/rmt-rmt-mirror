import kotlin.properties.Delegates

object Log {
    var level by Delegates.observable(1) { _, old, new -> println("level $old -> $new") }

    fun record(n: Int): Int {
        var seen by Delegates.observable(0) { _, old, new -> println("seen $old -> $new") }
        for (i in 0 until n) seen += i
        return seen
    }

    var limit by Delegates.vetoable(10) { _, _, new -> new >= 0 }

    fun clamp(v: Int): Int {
        var last by Delegates.vetoable(0) { _, old, new -> println("last $old -> $new"); new >= 0 }
        last = v
        last = -1
        return last + limit
    }
}

object Counter {
    fun run(): String {
        var total by Delegates.observable("") { _, old, new -> println("total '$old' -> '$new'") }
        total += "a"
        total += "b"
        return total
    }
}

fun main() {
    println(Log.record(4))
    Log.level = 3
    Log.limit = -2
    Log.limit = 6
    println(Log.clamp(5))
    println(Log.level)
    println(Log.limit)
    println(Counter.run())
}
