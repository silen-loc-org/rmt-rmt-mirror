// Library checkout: lateinit and lazy properties in a class, a data class with defaults and a copy chain, and Result handling.
data class Book(val isbn: String, val title: String, val copies: Int = 1)

class Member(val name: String, val limit: Int = 2) {
    private val loans = mutableListOf<Book>()
    var fines: Int = 0

    fun borrow(book: Book): Result<Book> {
        if (loans.size >= limit) return Result.failure(IllegalStateException("$name at limit $limit"))
        if (loans.any { it.isbn == book.isbn }) {
            return Result.failure(IllegalArgumentException("$name already has ${book.isbn}"))
        }
        loans.add(book)
        return Result.success(book)
    }

    fun giveBack(isbn: String): Boolean = loans.removeIf { it.isbn == isbn }

    fun loaned(): List<String> = loans.map { it.title }
}

class Library {
    private val shelf = linkedMapOf<String, Book>()
    lateinit var librarian: String
    val catalogueSize: Int by lazy {
        println("counting catalogue")
        shelf.size
    }

    fun stock(vararg books: Book) {
        for (b in books) shelf[b.isbn] = shelf[b.isbn]?.copy(copies = shelf.getValue(b.isbn).copies + b.copies) ?: b
    }

    fun take(isbn: String): Book? {
        val book = shelf[isbn] ?: return null
        if (book.copies == 0) return null
        shelf[isbn] = book.copy(copies = book.copies - 1)
        return shelf.getValue(isbn)
    }

    fun report(): String = shelf.values.joinToString("; ") { "${it.title}x${it.copies}" }
}

fun main() {
    val lib = Library()
    lib.librarian = "wen"
    lib.stock(
        Book("111", "Dune"),
        Book("222", "Emma", copies = 2),
        Book("111", "Dune", copies = 1),
    )
    println(lib.report())
    println("librarian=${lib.librarian}")
    println("size=${lib.catalogueSize}")
    println("size again=${lib.catalogueSize}")

    val ann = Member("ann")
    val bob = Member("bob", limit = 1)
    val dune = lib.take("111")
    println(dune)
    if (dune != null) {
        println(ann.borrow(dune).map { it.title })
        println(bob.borrow(dune).isSuccess)
    }
    println(ann.borrow(Book("222", "Emma")).getOrNull()?.copies)
    println(ann.borrow(Book("333", "Ulysses")).exceptionOrNull()?.message)
    println(bob.borrow(Book("222", "Emma")).exceptionOrNull()?.message)
    println(ann.loaned())
    println(ann.giveBack("111"))
    println(ann.giveBack("999"))
    println(ann.loaned())

    ann.fines += 15
    ann.fines *= 2
    println("fines=${ann.fines}")

    println(lib.take("nope"))
    println(lib.take("222")?.copies)
    println(lib.take("222")?.copies)
    println(lib.take("222")?.copies)
    println(lib.report())

    val copy = Book("9", "Copy").copy(title = "Copy II", copies = 0)
    println(copy)
    println(copy.copy() == copy)
    println(Book("9", "Copy") == copy)
    val results = listOf(Member("a").borrow(Book("1", "X")), Member("b").borrow(Book("1", "X")))
    println(results.count { it.isSuccess })
    println(results.map { it.getOrDefault(Book("0", "none")).title })
}
