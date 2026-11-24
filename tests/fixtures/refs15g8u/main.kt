import java.io.IOException

fun interface Extractor<in IN, out OUT> : (IN) -> OUT {
    @Throws(IOException::class)
    override operator fun invoke(target: IN): OUT

    @Throws(IOException::class)
    fun extract(target: IN): OUT = invoke(target)
}

interface Policy : (String) -> Boolean

object AllowAll : Policy {
    override fun invoke(origin: String): Boolean = true
}

fun anyOf(origins: List<String>): Policy = object : Policy {
    override fun invoke(origin: String): Boolean = origins.contains(origin)
}

fun interface Provider<out T> : () -> T?

class Creds(val user: String)

fun callProvider(provider: Provider<Creds>): () -> Creds? = provider::invoke

object Parser {
    val fn: () -> String = this::parse
    private fun parse(): String = "parsed"
}

object Holder {
    val tl = object : ThreadLocal<String>() {
        override fun initialValue(): String = "init"
    }
}

interface Marker
fun <M : Marker> M.tag(): M = this

fun main() {
    if (AllowAll("x")) println("all")
    println(anyOf(listOf("a", "b")))
    println(Parser.fn())
    println(Holder.tl.get())
}
