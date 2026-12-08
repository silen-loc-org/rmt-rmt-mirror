interface Lens<T> {
    fun get(): T
}

interface BiLens<T> : Lens<T>

interface Builder<T> {
    fun required(name: String, description: String? = null): Lens<T>
}

interface BiBuilder<T> : Builder<T> {
    override fun required(name: String, description: String?): BiLens<T>
}

class Spec(val value: String) : BiBuilder<String> {
    override fun required(name: String, description: String?): BiLens<String> = object : BiLens<String> {
        override fun get() = value + name
    }
}

object Header

inline fun Header.spec(upper: Boolean = true) = Spec(if (upper) "A" else "a")

val Header.ALLOW get() = Header.spec().required("Allow")

val Header.PLAIN get() = Spec("b").required("Plain")

fun main() {
    println(Header.ALLOW.get())
    println(Header.PLAIN.get())
}
