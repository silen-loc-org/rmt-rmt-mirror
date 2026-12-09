// Inner and nested classes, `this@Outer`, anonymous objects capturing locals.
class Outer(private val base: Int) {
    private var calls = 0

    inner class Adder(private val step: Int) {
        fun apply(x: Int): Int {
            calls++
            return x + step + base
        }
        fun outerCalls(): Int = this@Outer.calls
    }

    class Nested(val label: String) {
        fun twice(): String = label + label
    }

    fun makeCounter(): () -> Int {
        var n = base
        return object : () -> Int {
            override fun invoke(): Int {
                n += step()
                return n
            }
        }
    }

    private fun step(): Int = 2
}

interface Visitor<T> {
    fun visit(n: Int): T
}

fun collect(limit: Int): List<String> {
    val seen = mutableListOf<String>()
    val v = object : Visitor<String> {
        var count = 0
        override fun visit(n: Int): String {
            count++
            seen += "n$n#$count"
            return "v$n"
        }
    }
    val out = (1..limit).map { v.visit(it) }
    return out + seen
}

fun main() {
    val o = Outer(10)
    val a = o.Adder(5)
    println(a.apply(1))
    println(a.apply(2))
    println(a.outerCalls())
    val b = Outer(0).Adder(1)
    println(b.apply(0))
    println(Outer.Nested("ab").twice())
    val counter = o.makeCounter()
    println(counter())
    println(counter())
    println(collect(3))
    val greeter = object {
        val greeting = "hi"
        fun say(who: String) = "$greeting, $who"
    }
    println(greeter.say("you"))
    val pt = object {
        var x = 1
        var y = 2
    }
    pt.x += pt.y
    println(pt.x)
}
