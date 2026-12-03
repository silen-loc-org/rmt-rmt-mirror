import kotlin.time.Duration

@JvmInline
value class Id(val value: String)

inline fun <reified T> classOf(): Class<T> = T::class.java

fun duration() = classOf<Duration>()

fun id() = classOf<Id>()

fun main() {
    println(duration())
    println(id())
}
