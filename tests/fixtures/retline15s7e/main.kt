import java.io.InputStream
fun r1(s: String): String {
    return s.let { it.trim() }
}
fun r2(b: InputStream): Int {
    return b.use { it.available() }
}
fun r3(s: String): Int {
    return s.let { it.length }
}
fun r4(b: InputStream): Int = b.use { it.available() }
fun r5(s: String): Int {
    return s.run { length }
}
fun r6(b: InputStream): String {
    return b.use { it.toString() }
}
