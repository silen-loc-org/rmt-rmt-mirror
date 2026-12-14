interface Named {
    val name: String
    fun tag(): String
}

interface Priced {
    val price: Int
    fun cost(n: Int): Int
}

data class Product(override val name: String, override val price: Int) : Named, Priced {
    override fun tag(): String = "p"
    override fun cost(n: Int): Int = price * n
}

fun <T> pBoth(xs: List<T>): T? where T : Named, T : Priced =
    xs.minByOrNull { it.price }

fun <T> firstName(x: T): String where T : Named, T : Priced = x.name

fun <T> firstTag(x: T): String where T : Named, T : Priced = x.tag()

fun <T> secondPrice(x: T): Int where T : Named, T : Priced = x.price

fun <T> secondCost(x: T): Int where T : Named, T : Priced = x.cost(2)

fun takePriced(p: Priced): Int = p.price

fun <T> passSecond(x: T): Int where T : Named, T : Priced = takePriced(x)

fun <T> viaLocal(x: T): Int where T : Named, T : Priced {
    val y = x
    return y.price
}

fun <T> inLambda(xs: List<T>): List<Int> where T : Named, T : Priced = xs.map { it.price }

fun <T> inLambdaName(xs: List<T>): List<String> where T : Named, T : Priced = xs.map { it.name }

fun main() {
    println(pBoth(listOf(Product("a", 3))))
    println(firstName(Product("a", 3)))
    println(firstTag(Product("a", 3)))
    println(secondPrice(Product("a", 3)))
    println(secondCost(Product("a", 3)))
    println(passSecond(Product("a", 3)))
    println(viaLocal(Product("a", 3)))
    println(inLambda(listOf(Product("a", 3))))
    println(inLambdaName(listOf(Product("a", 3))))
}
