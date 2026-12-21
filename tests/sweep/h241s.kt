data class Book(val isbn: String, val title: String, val year: Int, val available: Boolean = true)

sealed interface LoanResult {
    data class Ok(val book: Book, val dueDay: Int) : LoanResult
    data class Unavailable(val isbn: String) : LoanResult
    data object Unknown : LoanResult
}

class Library(books: List<Book>) {
    private val shelf: MutableMap<String, Book> = books.associateBy { it.isbn }.toMutableMap()
    private val loans = mutableListOf<Pair<String, Int>>()
    val size: Int
        get() = shelf.size

    fun lend(isbn: String, today: Int): LoanResult {
        val book = shelf[isbn] ?: return LoanResult.Unknown
        if (!book.available) return LoanResult.Unavailable(isbn)
        shelf[isbn] = book.copy(available = false)
        loans += isbn to today
        return LoanResult.Ok(shelf.getValue(isbn), today + 14)
    }

    fun giveBack(isbn: String): Boolean {
        val idx = loans.indexOfFirst { it.first == isbn }
        if (idx < 0) return false
        loans.removeAt(idx)
        shelf.computeIfPresent(isbn) { _, b -> b.copy(available = true) }
        return true
    }

    fun oldest(): Book? = shelf.values.minByOrNull { it.year }

    fun titles(): String = shelf.values.sortedBy { it.title }.joinToString { it.title }
}

fun describe(r: LoanResult): String = when (r) {
    is LoanResult.Ok -> "ok: ${r.book.title} due ${r.dueDay}"
    is LoanResult.Unavailable -> "unavailable: ${r.isbn}"
    LoanResult.Unknown -> "unknown book"
}

fun main() {
    val lib = Library(
        listOf(
            Book("111", "Dune", 1965),
            Book("222", "Emma", 1815),
            Book("333", "Ulysses", 1922)
        )
    )
    println("size=${lib.size}")
    println(describe(lib.lend("111", 100)))
    println(describe(lib.lend("111", 101)))
    println(describe(lib.lend("999", 102)))
    println(describe(lib.lend("333", 103)))
    println(lib.giveBack("111"))
    println(lib.giveBack("111"))
    println(describe(lib.lend("111", 110)))
    println(lib.oldest())
    println(lib.titles())
    val b = Book("444", "Beloved", 1987)
    val (isbn, title) = b
    println("$isbn $title ${b.copy(year = 1988).year}")
    val result = lib.lend("222", 200)
    if (result is LoanResult.Ok) {
        println("loaned ${result.book.title} copy=${result.book.available}")
    }
    println(LoanResult.Unknown)
}
