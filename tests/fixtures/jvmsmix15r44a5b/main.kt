class Outer {
    companion object {
        @JvmStatic
        fun twice(x: Int): Int = x * 2

        @JvmStatic
        var count = 1

        fun bump(): Int {
            count = count + 1
            return twice(count)
        }

        @JvmStatic
        val tag = 3

        @JvmStatic
        fun later() = tag
    }
}

fun main() {
    println(Outer.bump())
    println(Outer.count)
    println(Outer.later())
    println(Outer.twice(Outer.tag))
}
