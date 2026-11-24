package demo

import java.util.zip.Deflater

interface Body {
    val data: String
}
class StreamBody(override val data: String) : Body

sealed class Mode(internal val compress: (Body) -> String) {
    class Fast(level: Int = Deflater.DEFAULT_COMPRESSION) : Mode({ "$level:${it.data}" })
    class Mixed(level: Int = Deflater.DEFAULT_COMPRESSION) : Mode({ b ->
        if (b is StreamBody) {
            b.tag(level)
        } else {
            b.tag(0)
        }
    })
}

fun Body.tag(n: Int): String = "$n:${this.data}"

interface StopMode {
    data object Immediate : StopMode
}

class Server(val port: Int = 8000, val stopMode: StopMode = StopMode.Immediate)

object Auth {
    operator fun invoke(user: String, pass: String): () -> () -> String = Auth("$user:$pass")
    operator fun invoke(token: String): () -> () -> String = { { token } }
}

interface Extractor<in IN, out OUT> {
    @Throws(IllegalStateException::class)
    fun extract(target: IN): OUT = invoke(target)
    operator fun invoke(target: IN): OUT
}

open class MyLens<in IN : Any, out FINAL>(
    val name: String,
    private val get: (IN) -> FINAL
) : Extractor<IN, FINAL>, Iterable<String> {
    override fun iterator(): Iterator<String> = listOf(name).iterator()
    override operator fun invoke(target: IN): FINAL = get(target)
    internal fun rename(next: String): MyLens<IN, FINAL> = MyLens(next, get)
}

interface ProtoTx<R> {
    val response: R
    fun label(name: String): String? = name
    val routingGroup: String get() = "default"
}

data class HttpTx(override val response: String) : ProtoTx<String>

interface Router {
    val desc: String
    fun run(): Boolean
}

fun makeRouter(desc: String, flag: Boolean, pred: () -> Boolean): Router = object : Router {
    override val desc = desc
    init {
        if (flag) {
            val msg = "|hello\n|world".trimMargin()
            println(msg)
        }
    }
    override fun run(): Boolean = pred()
    override fun toString(): String = desc
}

data class Code(val n: Int)

fun findCode(items: List<Code>, target: Int): Code? = items.firstOrNull { it.n == target }

fun main() {
    println(Mode.Fast().compress(StreamBody("a")))
    println(Mode.Mixed().compress(StreamBody("b")))
    println(Server().port)
    println(Auth("u", "p")()())
    val l = MyLens<String, Int>("len") { it.length }.rename("size")
    println(l.extract("abc"))
    println(HttpTx("ok").routingGroup)
    val r = makeRouter("r", false) { true }
    println(r.desc + r.run())
    println(findCode(listOf(Code(1), Code(2)), 2)?.n)
}
