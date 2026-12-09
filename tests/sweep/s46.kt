class K { companion object { const val X = 3; fun make() = K() }; val y = X * 2 }
fun main() { println(K.make().y) }
