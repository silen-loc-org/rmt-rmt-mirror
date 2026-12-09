fun f(): Int {
    try { println(1) } finally { return 2 }
}
fun main() { println(f()) }
