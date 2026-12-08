import java.io.InputStream

class Body(val stream: InputStream)

sealed class Mode : (InputStream) -> Body {
    data object Memory : Mode() {
        override fun invoke(stream: InputStream): Body = Body(stream)
    }
}

class Conn {
    var length = 0L
}

fun read(mode: Mode, stream: InputStream): Body = mode(stream)

fun length(conn: Conn, header: String?) {
    header?.toLongOrNull()?.let { conn.length = it }
}

fun configure(conn: Conn, header: String?) = conn.apply {
    header?.toLongOrNull()?.let { length = it }
}
