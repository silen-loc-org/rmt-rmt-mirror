import java.io.InputStream

fun first(input: InputStream): Int {
    val reader = input.reader()
    return reader.read()
}

fun main() {
    println(first(System.`in`))
}
