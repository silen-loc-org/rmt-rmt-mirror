// A vararg constructor parameter (row 15u38v): the constructor and a member take `vararg`, and spread
// arguments (an array, a `toTypedArray()` of a list) are passed into the constructor call.
class Bag(vararg items: String) {
    private val contents: List<String> = items.toList()
    val count: Int get() = contents.size
    fun with(vararg more: String): Bag = Bag(*contents.toTypedArray(), *more)
    override fun toString(): String = contents.joinToString(",", "Bag[", "]")
}

class Nums(vararg v: Int) {
    val total: Int = v.sum()
}

fun main() {
    val bag = Bag("pen", "ink")
    println(bag)
    println(bag.with("pad", "cap"))
    println(bag.with("pad").count + Bag().count)
    val arr = arrayOf("p", "q")
    println(Bag(*arr, "r"))
    println(Nums(*intArrayOf(4, 5), 6).total)
}
