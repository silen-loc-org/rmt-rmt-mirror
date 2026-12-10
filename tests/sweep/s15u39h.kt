// Object expressions that capture the code around them: a `var` (`Ref.IntRef` cell, written by a method),
// a `String` `var`, and a `val` parameter read by a computed getter of a second interface.
interface Counter {
    val value: Int
    fun bump(): Int
}

interface Named {
    val label: String
}

fun counterFrom(start: Int): Counter {
    var ticks = start
    val counter = object : Counter {
        override val value: Int get() = ticks
        override fun bump(): Int {
            ticks += 3
            return ticks
        }
    }
    return counter
}

fun namedWith(prefix: String, n: Int): Named {
    var seen = 0
    val named = object : Named {
        override val label: String get() = prefix + seen + "/" + n
    }
    seen += 2
    return named
}

fun trail(start: String): Pair<Named, Counter> {
    var text = start
    val pair = Pair(
        object : Named {
            override val label: String get() = text
        },
        object : Counter {
            override val value: Int get() = text.length
            override fun bump(): Int {
                text = text + "+"
                return value
            }
        },
    )
    return pair
}

fun main() {
    val c = counterFrom(4)
    println(c.bump())
    println(c.value)
    println(c.bump())
    println(c.value)
    val n = namedWith("n", 9)
    println(n.label)
    val (name, counter) = trail("ab")
    println(name.label)
    println(counter.bump())
    println(name.label)
    println(counter.value)
}
