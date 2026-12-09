fun strs(vararg xs: String): Int = xs.size

fun refMixed(): Int { val s = arrayOf("p", "q"); return strs("r", *s) }

fun main() {
    println(refMixed())
}
