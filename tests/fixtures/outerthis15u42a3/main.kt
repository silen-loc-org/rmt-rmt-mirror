class Outer {
    val prop = 5
    fun outerFun(): Int = 3
    inner class Cursor {
        private val pending = ArrayList<Int>().apply { add(outerFun()) }
        private val fromProp = ArrayList<Int>().apply { add(prop) }
        fun make(): ArrayList<Int> = ArrayList<Int>().apply { add(outerFun()) }
    }
}

fun main() {
    val cursor = Outer().Cursor()
    println(cursor.make())
}
