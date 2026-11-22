import kotlin.time.Duration

class Box<T>(val v: T)

fun same(b: Box<Duration>): Box<Duration> = b

fun main() {
    println(same(Box(Duration.ZERO)).v)
}
