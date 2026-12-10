// An object expression captures a `val` parameter and a `var` of the function around it: a computed
// getter reads them, and a method writes the `Int` `var` (a `Ref.IntRef` cell) and reads the `String` one.
interface Clock {
    val now: Int
    fun tick(): Int
}

fun makeVal(base: Int, name: String): Clock {
    val c = object : Clock {
        override val now: Int get() = base + name.length
        override fun tick(): Int = now * 2
    }
    return c
}

fun makeVar(start: Int): Clock {
    var ticks = start
    val c = object : Clock {
        override val now: Int get() = ticks
        override fun tick(): Int {
            ticks += 1
            return ticks
        }
    }
    return c
}

fun makeStr(start: String): Clock {
    var label = start
    val c = object : Clock {
        override val now: Int get() = label.length
        override fun tick(): Int {
            label = label + "!"
            return now
        }
    }
    return c
}

fun main() {
    val a = makeVal(3, "ab")
    println(a.now)
    println(a.tick())
    val b = makeVar(5)
    println(b.tick())
    println(b.now)
    val s = makeStr("hey")
    println(s.tick())
    println(s.now)
}
