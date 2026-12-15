// Interface delegation to a class-typed delegate expression: the delegated members are called on the
// class with invokevirtual, not on the interface (kotlinc output of sweep e12's `Shelf`).
interface Catalog {
    val size: Int
    fun titles(): List<String>
    fun describe(): String = "catalog of $size"
}

class BookList(private val books: List<String>) : Catalog {
    override val size: Int get() = books.size
    override fun titles(): List<String> = books
}

class Shelf(books: List<String>) : Catalog by BookList(books) {
    fun first(): String? = null
}

fun main() {
    val shelf = Shelf(listOf("Dune", "Emma"))
    println(shelf.size)
    println(shelf.describe())
    println(shelf.titles())
    println(shelf.first())
}
