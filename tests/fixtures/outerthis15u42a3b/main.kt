class Outer {
    fun outerFun(): Int = 3
    inner class Cursor {
        private val xs = ArrayList<Int>().let { it.add(outerFun()); it }
        fun make(): ArrayList<Int> = ArrayList<Int>().let { it.add(outerFun()); it }
    }
}

fun main() {
    val cursor = Outer().Cursor()
    println(cursor.make())
}
