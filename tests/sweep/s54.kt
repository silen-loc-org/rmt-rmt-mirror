enum class Dir { N, S }
fun turn(d: Dir) = when (d) { Dir.N -> Dir.S; Dir.S -> Dir.N }
fun main() { println(turn(Dir.N)) }
