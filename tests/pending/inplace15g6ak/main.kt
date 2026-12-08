fun ByteArray.text(): String = String(this)

fun main() {
    println(byteArrayOf(104, 105).text())
}
