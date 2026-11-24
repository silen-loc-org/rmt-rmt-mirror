import java.io.ByteArrayOutputStream
import java.io.OutputStream
import java.util.zip.GZIPOutputStream

const val MAX_SIZE = 10 * 1024

data class Tag(private val name: String) {
    override fun toString(): String = name
}

class ETag(val value: String, val weak: Boolean = false) {
    fun header(): String = (if (weak) "W/" else "") + "\"$value\""
}

interface Get<in IN, out OUT> {
    fun get(target: IN): OUT
    fun extract(target: IN): OUT = get(target)
}

interface Put<in IN, in OUT> {
    fun <R : OUT> put(value: IN, target: R): R
    fun <R : OUT> inject(value: IN, target: R): R = put(value, target)
}

interface Both<in IN, OUT> : Get<IN, OUT>, Put<OUT, IN>

class WithPrivate {
    companion object {
        private val SECRET = listOf("a", "b")
    }
    fun count(): Int = SECRET.size
}

interface Holder {
    fun current(): String

    companion object {
        internal val TL = object : ThreadLocal<String>() {
            override fun initialValue(): String = "v"
        }
        val DEFAULT: Holder = object : Holder {
            override fun current(): String = TL.get()
        }
    }
}

object Outer {
    object Inner {
        fun show(s: String): String = s.wrap()
    }
    private fun String.wrap(): String = "[$this]"
}

fun gzipWith(out: OutputStream, level: Int): GZIPOutputStream = object : GZIPOutputStream(out) {
    init {
        def.setLevel(level)
    }
}

fun limit(n: Long = MAX_SIZE.toLong()): Long = n

fun main() {
    println(Tag("ok").toString())
    println(ETag("abc", true).header())
    println(WithPrivate().count())
    println(Holder.DEFAULT.current())
    println(Outer.Inner.show("hi"))
    println(gzipWith(ByteArrayOutputStream(), 1) != null)
    println(limit())
}
