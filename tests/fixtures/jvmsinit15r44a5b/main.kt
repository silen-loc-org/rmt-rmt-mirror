class Outer {
    companion object {
        @JvmStatic
        var flag = false

        @JvmStatic
        val zero = 0

        @JvmStatic
        val text = "x"
    }
}

fun main() {
    Outer.flag = true
    println(Outer.flag)
    println(Outer.zero + Outer.text.length)
}
