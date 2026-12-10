class Outer {
    companion object {
        @JvmField
        var raw = 4
        @JvmField
        var big = 1L
        fun inside(): Int {
            ++raw
            return ++raw
        }
    }
    fun member(): Int = ++raw
}

class Other {
    fun go(): Int {
        val x = ++Outer.raw
        ++Outer.raw
        Outer.big = Outer.big + 3L
        val y = --Outer.raw + x
        return y + ++Outer.raw
    }
}

fun top(): Long = ++Outer.big

fun main() {
    println(Other().go())
    println(top())
    println(Outer.inside())
    println(Outer().member())
    println(--Outer.raw)
}
