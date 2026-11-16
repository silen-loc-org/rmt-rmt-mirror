class G(val a: Int) {
    val doubled: Int get() = a * 2
    fun twice(): Int = doubled + 1
}

fun main() {
    println(G(3).doubled)
}
