// A media library: an interface with a property and a default method, a class that delegates the
// interface to another instance with `by`, a Map-backed property with `by map`, and data class copies.
interface Catalog {
    val size: Int
    fun titles(): List<String>
    fun describe(): String = "catalog of $size"
}

data class Book(val title: String, val pages: Int)

class BookList(private val books: List<Book>) : Catalog {
    override val size: Int get() = books.size
    override fun titles(): List<String> = books.map { it.title }
}

class LoggedCatalog(private val inner: Catalog, private val sink: MutableList<String>) : Catalog by inner {
    override fun titles(): List<String> {
        sink.add("titles()")
        return inner.titles()
    }

    override fun describe(): String = "logged " + inner.describe()
}

class Settings(private val values: Map<String, Any>) {
    val theme: String by values.mapValues { it.value.toString() }.withDefault { "none" }
    val volume: Int by lazy { values["volume"] as Int }
    val lang: String by values.withDefault { "en" }.let { m -> lazy { m.getValue("lang").toString() } }

    companion object {
        fun from(vararg pairs: Pair<String, Any>): Settings = Settings(mapOf(*pairs))
    }
}

class Shelf(books: List<Book>) : Catalog by BookList(books) {
    fun longest(): Book? = null
}

fun main() {
    val raw = listOf(Book("Dune", 412), Book("Emma", 474), Book("Ulysses", 730))
    val plain = BookList(raw)
    println(plain.describe())
    println(plain.titles())
    val sink = mutableListOf<String>()
    val logged = LoggedCatalog(plain, sink)
    println(logged.describe())
    println(logged.titles())
    println(logged.size)
    println(sink)
    val shelf = Shelf(raw)
    println(shelf.size)
    println(shelf.describe())
    println(shelf.longest())
    println(shelf.titles().sorted())
    val s = Settings.from("theme" to "dark", "volume" to 7)
    println(s.theme)
    println(s.volume + 1)
    println(s.lang)
    val copy = raw[0].copy(pages = raw[0].pages + 1)
    println(copy)
    println(raw[0])
    println(raw.map { it.pages }.sum())
    println(raw.maxByOrNull { it.pages }?.title)
    println(raw.sortedBy { it.title }.map { it.title })
}
