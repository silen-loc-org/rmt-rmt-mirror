open class Base(val n: Int) {
    open fun value(): Int = n
    fun twice(): Int = value() * 2
}

open class Middle(k: Int) : Base(k + 1) {
    override fun value(): Int = super.value() + 10
}

class Leaf(val label: String) : Middle(4) {
    open fun tag(): String = "leaf $label"
}

fun main() {
    println(Leaf("a").value())
    println(Leaf("b").twice())
    println(Leaf("c").tag())
    println(Middle(1).value())
}
